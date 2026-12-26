// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of scripts for goods, buildings and people, and what each of them is in every game.
//!
//! A thing that several games have has one name in all of them; [`crate::words`] has the names of
//! buildings and goods, the rest is here. What only one game has, or a certain kind of it, is
//! `s4:medic`, `s3:cannon`. Groups (`food`, `towers`) are several things at once.
//!
//! **Names are for ever**, and never get another meaning. `iron-mine` is `iron_mine`.

use super::names_wl::{self, InWl};
use crate::GameId;
use crate::words::{self as common, Text};
use std::collections::HashMap;
use std::sync::LazyLock;
use wusel_formats::defines;
use wusel_s2::data::{BuildingType as House2, Good as Good2, Job, SOLDIERS};
use wusel_s3::kinds::{BuildingKind, Good, MovableKind};
use wusel_s3::magic::Spell;

/// What a word is in Settlers IV, by the numbers of its files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct In4 {
    pub goods: Vec<u8>,
    pub houses: Vec<u16>,
    pub people: Vec<u16>,
    pub vehicles: Vec<u8>,
    pub spells: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct In3 {
    pub goods: Vec<Good>,
    pub houses: Vec<BuildingKind>,
    /// Machines and ships, too.
    pub people: Vec<MovableKind>,
    pub spells: Vec<Spell>,
}

/// In The Settlers II, and in the first game, which has less of everything.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct In2 {
    pub goods: Vec<Good2>,
    pub houses: Vec<House2>,
    /// Soldiers begin with the lowest rank.
    pub people: Vec<Job>,
    pub ships: bool,
}

/// Everything that is meant with a word, or with several.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct What {
    pub land: bool,
    /// What grows and lies on the land, whoever owns that.
    pub trees: bool,
    pub rocks: bool,
    pub s4: In4,
    pub s3: In3,
    pub s2: In2,
    pub wl: InWl,
}

fn join<T: PartialEq + Copy>(to: &mut Vec<T>, more: &[T]) {
    for &x in more {
        if !to.contains(&x) {
            to.push(x);
        }
    }
}

impl What {
    fn add(&mut self, other: &What) {
        self.land |= other.land;
        self.trees |= other.trees;
        self.rocks |= other.rocks;
        join(&mut self.s4.goods, &other.s4.goods);
        join(&mut self.s4.houses, &other.s4.houses);
        join(&mut self.s4.people, &other.s4.people);
        join(&mut self.s4.vehicles, &other.s4.vehicles);
        join(&mut self.s4.spells, &other.s4.spells);
        join(&mut self.s3.goods, &other.s3.goods);
        join(&mut self.s3.houses, &other.s3.houses);
        join(&mut self.s3.people, &other.s3.people);
        join(&mut self.s3.spells, &other.s3.spells);
        join(&mut self.s2.goods, &other.s2.goods);
        join(&mut self.s2.houses, &other.s2.houses);
        join(&mut self.s2.people, &other.s2.people);
        self.s2.ships |= other.s2.ships;
        join(&mut self.wl.goods, &other.wl.goods);
        join(&mut self.wl.houses, &other.wl.houses);
        join(&mut self.wl.people, &other.wl.people);
        self.wl.ships |= other.wl.ships;
    }

    pub fn is_in(&self, game: GameId) -> bool {
        let own = match game {
            GameId::S4 => self.s4 != In4::default(),
            GameId::S3 => self.s3 != In3::default(),
            GameId::S2 | GameId::S1 => self.s2 != In2::default(),
            GameId::Wl => self.wl != InWl::default(),
        };
        own || self.land || self.has_nature()
    }

    pub fn has_nature(&self) -> bool {
        self.trees || self.rocks
    }

    pub fn has_goods(&self) -> bool {
        !self.s4.goods.is_empty() || !self.s3.goods.is_empty() || !self.s2.goods.is_empty() || !self.wl.goods.is_empty()
    }

    pub fn has_houses(&self) -> bool {
        !self.s4.houses.is_empty() || !self.s3.houses.is_empty() || !self.s2.houses.is_empty() || !self.wl.houses.is_empty()
    }

    pub fn has_units(&self) -> bool {
        let in_wl = self.wl.ships || !self.wl.people.is_empty();
        !self.s4.people.is_empty() || !self.s4.vehicles.is_empty() || !self.s3.people.is_empty() || self.s2.has_units() || in_wl
    }

    pub fn has_spells(&self) -> bool {
        !self.s4.spells.is_empty() || !self.s3.spells.is_empty()
    }
}

impl In2 {
    pub fn has_units(&self) -> bool {
        self.ships || !self.people.is_empty()
    }
}

pub struct Word {
    pub name: String,
    /// For words of all games and groups; those of a single game have their names in its files.
    pub text: Option<&'static Text>,
    /// Several different things.
    pub is_group: bool,
    pub what: What,
}

use BuildingKind as B;
use MovableKind as M;

/// What the buildings of [`common::BUILDINGS`] are in Settlers III.
#[rustfmt::skip]
const HOUSES_3: &[(&str, &[BuildingKind])] = &[
    ("woodcutter", &[B::Lumberjack]), ("forester", &[B::Forester]), ("sawmill", &[B::Sawmill]),
    ("stonecutter", &[B::Stonecutter]), ("well", &[B::Waterworks]), ("fisher", &[B::Fisher]),
    ("farm", &[B::Farm]), ("mill", &[B::Mill]), ("bakery", &[B::Baker]), ("ranch", &[B::PigFarm]),
    ("slaughterhouse", &[B::Slaughterhouse]), ("brewery", &[B::Brewery]),
    ("drink", &[B::Winegrower, B::Brewery, B::RiceFarm, B::Distillery, B::Beekeeping, B::MeadBrewery, B::AgaveFarm, B::AgaveDistillery, B::SunflowerFarm, B::OilPress]),
    ("coal_mine", &[B::CoalMine]), ("iron_mine", &[B::IronMine]), ("gold_mine", &[B::GoldMine]),
    ("stone_mine", &[B::StoneMine]), ("sulfur_mine", &[B::SulfurMine]), ("charcoal_maker", &[B::CharcoalBurner]),
    ("iron_smelter", &[B::IronMelt]), ("gold_smelter", &[B::GoldMelt]), ("toolsmith", &[B::Toolsmith]),
    ("weaponsmith", &[B::Weaponsmith]), ("barracks", &[B::Barrack]), ("siege_workshop", &[B::MachineHall]),
    ("healer", &[B::Hospital]), ("home_small", &[B::SmallResidence]), ("home", &[B::MediumResidence]),
    ("home_big", &[B::BigResidence]), ("temple_small", &[B::Temple]), ("temple_big", &[B::BigTemple]),
    ("storehouse", &[B::Stock]), ("market", &[B::MarketPlace]), ("donkey_farm", &[B::DonkeyFarm]),
    ("harbour", &[B::Harbor]), ("shipyard", &[B::Dockyard]), ("lookout", &[B::LookoutTower]),
    ("tower", &[B::Tower]), ("tower_big", &[B::BigTower]), ("castle", &[B::Castle]),
];

/// What they are in Settlers IV where [`common::Thing::s4`] says too little: a harbour and a
/// shipyard have a number for each way they can face.
#[rustfmt::skip]
const HOUSES_4: &[(&str, &[u16])] = &[
    ("drink", &[35, 36, 37, 38, 39, 81, 82]), ("donkey_farm", &[13]), ("harbour", &[32, 52, 53, 54, 55, 56, 57, 78, 79]),
    ("shipyard", &[31, 58, 59, 60, 61, 62, 63, 76, 77]), ("statue", &[64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75]),
];

/// More for The Settlers II than [`common::Thing::s2`] says: what comes nearest there.
const HOUSES_2: &[(&str, &[House2])] =
    &[("tower", &[House2::Watchtower]), ("castle", &[House2::Fortress]), ("gold_smelter", &[House2::Mint])];

/// (What gold becomes there are coins, and they do what gold bars do elsewhere: soldiers get better.)
const GOODS_2: &[(&str, Good2)] = &[("fishing_rod", Good2::RodAndLine), ("animal", Good2::Ham), ("gold", Good2::Coins)];

const PEOPLE_2: &[(&str, &[Job])] = &[
    ("carrier", &[Job::Helper]),
    ("digger", &[Job::Planner]),
    ("builder", &[Job::Builder]),
    ("swordsman", &SOLDIERS),
    ("geologist", &[Job::Geologist]),
    ("donkey", &[Job::PackDonkey]),
];

const GOODS_3: &[(&str, Good)] = &[
    ("log", Good::Trunk),
    ("board", Good::Plank),
    ("stone", Good::Stone),
    ("fish", Good::Fish),
    ("grain", Good::Crop),
    ("flour", Good::Flour),
    ("water", Good::Water),
    ("bread", Good::Bread),
    ("meat", Good::Meat),
    ("beer", Good::Keg),
    ("coal", Good::Coal),
    ("iron_ore", Good::IronOre),
    ("gold_ore", Good::GoldOre),
    ("sulfur", Good::Sulfur),
    ("iron", Good::Iron),
    ("gold", Good::Gold),
    ("sword", Good::Sword),
    ("bow", Good::Bow),
    ("axe", Good::Axe),
    ("saw", Good::Saw),
    ("pickaxe", Good::Pick),
    ("shovel", Good::Blade),
    ("hammer", Good::Hammer),
    ("scythe", Good::Scythe),
];

/// More goods. Those with several numbers: every people has its own.
#[rustfmt::skip]
const MORE_GOODS: &[(&str, &[u8], &[Good], Text)] = &[
    ("fishing_rod", &[27], &[Good::FishingRod], ["Fishing rods", "Angeln", "Cañas de pescar", "Cannes à pêche", "Удочки", "钓竿", "Wędki"]),
    ("animal", &[13, 26, 30, 39], &[Good::Pig], ["Animals for slaughter", "Schlachttiere", "Animales de matadero", "Animaux de boucherie", "Убойный скот", "待宰牲畜", "Zwierzęta rzeźne"]),
    ("gunpowder", &[17], &[Good::GunPowder], ["Gunpowder", "Schießpulver", "Pólvora", "Poudre à canon", "Порох", "火药", "Proch"]),
    ("honey", &[19], &[Good::Honey], ["Honey", "Honig", "Miel", "Miel", "Мёд", "蜂蜜", "Miód"]),
    ("spear", &[], &[Good::Spear], ["Spears", "Speere", "Lanzas", "Lances", "Копья", "长矛", "Włócznie"]),
    ("gems", &[], &[Good::Gems], ["Gems", "Edelsteine", "Gemas", "Pierres précieuses", "Самоцветы", "宝石", "Kamienie szlachetne"]),
    ("rice", &[], &[Good::Rice], ["Rice", "Reis", "Arroz", "Riz", "Рис", "稻米", "Ryż"]),
    ("temple_drink", &[37, 23, 35, 41], &[Good::Wine, Good::Mead, Good::Keg, Good::Liquor, Good::AgaveSpirit, Good::SunflowerOil],
        ["Drink for the temple", "Getränk für den Tempel", "Bebida para el templo", "Boisson pour le temple", "Напиток для храма", "神庙饮品", "Napój dla świątyni"]),
];

struct Unit(&'static str, &'static [u16], &'static [u8], &'static [MovableKind], Text);

/// People, ships and machines. Soldiers begin with the lowest level.
#[rustfmt::skip]
const UNITS: &[Unit] = &[
    Unit("carrier", &[1], &[], &[M::Bearer], ["Carrier", "Träger", "Porteador", "Porteur", "Носильщик", "搬运工", "Tragarz"]),
    Unit("digger", &[2], &[], &[M::Digger], ["Digger", "Planierer", "Excavador", "Terrassier", "Землекоп", "挖掘工", "Kopacz"]),
    Unit("builder", &[3], &[], &[M::Bricklayer], ["Builder", "Bauarbeiter", "Constructor", "Bâtisseur", "Строитель", "建筑工", "Budowniczy"]),
    Unit("swordsman", &[29, 30, 31], &[], &[M::Swordsman1, M::Swordsman2, M::Swordsman3], ["Swordsman", "Schwertkämpfer", "Espadachín", "Épéiste", "Мечник", "剑士", "Miecznik"]),
    Unit("bowman", &[32, 33, 34], &[], &[M::Bowman1, M::Bowman2, M::Bowman3], ["Bowman", "Bogenschütze", "Arquero", "Archer", "Лучник", "弓箭手", "Łucznik"]),
    // (every people has its own)
    Unit("special_soldier", &[35, 36, 37, 38, 39, 40, 41, 42, 43, 61, 62, 63], &[],
        &[M::Pikeman1, M::Pikeman2, M::Pikeman3, M::AxeWarrior1, M::AxeWarrior2, M::AxeWarrior3, M::Blowgunner1, M::Blowgunner2, M::Blowgunner3,
          M::BackpackCatapultist1, M::BackpackCatapultist2, M::BackpackCatapultist3, M::Medic1, M::Medic2, M::Medic3],
        ["Special soldier", "Spezialsoldat", "Soldado especial", "Soldat spécial", "Особый воин", "特殊士兵", "Żołnierz specjalny"]),
    Unit("squad_leader", &[44], &[], &[], ["Squad leader", "Truppenführer", "Jefe de escuadra", "Chef d'escouade", "Командир отряда", "队长", "Dowódca"]),
    Unit("priest", &[45], &[], &[M::Mage], ["Priest", "Priester", "Sacerdote", "Prêtre", "Жрец", "祭司", "Kapłan"]),
    Unit("pioneer", &[47], &[], &[M::Pioneer], ["Pioneer", "Pionier", "Pionero", "Pionnier", "Первопроходец", "拓荒者", "Pionier"]),
    Unit("geologist", &[49], &[], &[M::Geologist], ["Geologist", "Geologe", "Geólogo", "Géologue", "Геолог", "地质学家", "Geolog"]),
    Unit("thief", &[48], &[], &[M::Thief], ["Thief", "Dieb", "Ladrón", "Voleur", "Вор", "盗贼", "Złodziej"]),
    Unit("gardener", &[50], &[], &[], ["Gardener", "Gärtner", "Jardinero", "Jardinier", "Садовник", "园丁", "Ogrodnik"]),
    Unit("saboteur", &[46], &[], &[], ["Saboteur", "Saboteur", "Saboteador", "Saboteur", "Диверсант", "破坏者", "Sabotażysta"]),
    Unit("donkey", &[60], &[], &[M::Donkey, M::WhiteflaggedDonkey], ["Donkey", "Esel", "Burro", "Âne", "Осёл", "驴", "Osioł"]),
    Unit("warship", &[], &[1], &[], ["Warship", "Kriegsschiff", "Barco de guerra", "Navire de guerre", "Военный корабль", "战舰", "Okręt wojenny"]),
    Unit("ferry", &[], &[2], &[M::Ferry], ["Ferry", "Fähre", "Transbordador", "Bac", "Паром", "渡船", "Prom"]),
    Unit("trade_ship", &[], &[3], &[M::CargoShip], ["Trading ship", "Handelsschiff", "Barco mercante", "Navire marchand", "Торговый корабль", "商船", "Statek handlowy"]),
    Unit("war_machine", &[], &[4], &[M::Catapult, M::Ballista, M::Cannon, M::Gong, M::ThorsHammer, M::PowderThrower, M::ArrowThrower, M::StoneThrower],
        ["War machine", "Kriegsmaschine", "Máquina de guerra", "Machine de guerre", "Военная машина", "战争机器", "Machina wojenna"]),
    Unit("cart", &[], &[5], &[], ["Cart", "Karren", "Carro", "Chariot", "Повозка", "手推车", "Wóz"]),
];

/// The spells of Settlers IV, in the order of its numbers.
const SPELLS_4: [&str; 8] = ["gift", "exchange", "food", "land", "defence", "attack", "soldiers", "special"];

/// What a player's game can have, besides things.
pub const ABILITIES: [&str; 8] = ["ships", "magic", "roads", "vehicles", "free_soldiers", "levels", "treaties", "fog"];

/// `iron-mine` and `Iron mine` as `iron_mine`.
pub fn plain(name: &str) -> String {
    let small = name.trim().to_lowercase();
    small.chars().map(|c| if c == '-' || c == ' ' { '_' } else { c }).collect()
}

/// `SETTLER_BOWMAN_02` without its first part and its level.
fn bare(symbol: &str, prefix: &str) -> String {
    let name = symbol.strip_prefix(prefix).unwrap_or(symbol).to_lowercase();
    let levels = ["_01", "_02", "_03", "_l1", "_l2", "_l3"];
    levels.iter().find_map(|l| name.strip_suffix(l)).unwrap_or(&name).to_owned()
}

/// `RomanEye` as `roman_eye`.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

struct Words {
    all: Vec<Word>,
    by_name: HashMap<String, usize>,
}

static WORDS: LazyLock<Words> = LazyLock::new(|| {
    let mut all: Vec<Word> = Vec::new();
    let find = |list: &[(&str, &[BuildingKind])], name: &str| list.iter().find(|x| x.0 == name).map_or(Vec::new(), |x| x.1.to_vec());
    for thing in &common::BUILDINGS {
        let name = plain(thing.name);
        let more = HOUSES_4.iter().find(|x| x.0 == name).map(|x| x.1.to_vec());
        let houses = more.unwrap_or_else(|| Vec::from_iter((thing.s4 != 0).then_some(thing.s4)));
        let houses2 = match thing.s2 {
            common::Two::Building(b) => vec![b],
            _ => HOUSES_2.iter().find(|x| x.0 == name).map_or(Vec::new(), |x| x.1.to_vec()),
        };
        let what = What {
            s4: In4 { houses, ..In4::default() },
            s3: In3 { houses: find(HOUSES_3, &name), ..In3::default() },
            s2: In2 { houses: houses2, ..In2::default() },
            ..What::default()
        };
        all.push(Word { is_group: name == "drink", name, text: Some(&thing.text), what });
    }
    for thing in &common::GOODS {
        let name = plain(thing.name);
        let goods = Vec::from_iter((thing.s4 != 0).then_some(thing.s4 as u8));
        let goods3 = GOODS_3.iter().filter(|x| x.0 == name).map(|x| x.1).collect();
        let goods2 = match thing.s2 {
            common::Two::Good(g) => vec![g],
            _ => GOODS_2.iter().filter(|x| x.0 == name).map(|x| x.1).collect(),
        };
        let what = What {
            s4: In4 { goods, ..In4::default() },
            s3: In3 { goods: goods3, ..In3::default() },
            s2: In2 { goods: goods2, ..In2::default() },
            ..What::default()
        };
        all.push(Word { name, text: Some(&thing.text), is_group: false, what });
    }
    for (name, s4, s3, text) in MORE_GOODS {
        let goods2 = GOODS_2.iter().filter(|x| x.0 == *name).map(|x| x.1).collect();
        let what = What {
            s4: In4 { goods: s4.to_vec(), ..In4::default() },
            s3: In3 { goods: s3.to_vec(), ..In3::default() },
            s2: In2 { goods: goods2, ..In2::default() },
            ..What::default()
        };
        all.push(Word { name: (*name).into(), text: Some(text), is_group: false, what });
    }
    for Unit(name, people, vehicles, s3, text) in UNITS {
        let s4 = In4 { people: people.to_vec(), vehicles: vehicles.to_vec(), ..In4::default() };
        let people2 = PEOPLE_2.iter().find(|x| x.0 == *name).map_or(Vec::new(), |x| x.1.to_vec());
        let s2 = In2 { people: people2, ships: *name == "trade_ship", ..In2::default() };
        let what = What { s4, s3: In3 { people: s3.to_vec(), ..In3::default() }, s2, ..What::default() };
        all.push(Word { name: (*name).into(), text: Some(text), is_group: false, what });
    }
    for w in &mut all {
        w.what.wl = names_wl::of(&w.name);
    }
    // what a single game calls its things
    let mut own: Vec<(String, What)> = Vec::new();
    let mut put = |name: String, what: What| match own.iter_mut().find(|o| o.0 == name) {
        Some(o) => o.1.add(&what),
        None => own.push((name, what)),
    };
    let symbols = |list: &'static [(i32, &'static str)]| list.iter().filter(|x| x.0 > 0);
    let in4 = |s4: In4| What { s4, ..What::default() };
    for &(n, name) in symbols(defines::GOODS) {
        put(format!("s4:{}", bare(name, "GOOD_")), in4(In4 { goods: vec![n as u8], ..In4::default() }));
    }
    for &(n, name) in symbols(defines::BUILDING_TYPES) {
        put(format!("s4:{}", bare(name, "BUILDING_")), in4(In4 { houses: vec![n as u16], ..In4::default() }));
    }
    for &(n, name) in symbols(defines::SETTLER_TYPES).filter(|x| is_somebody(x.0 as u16)) {
        put(format!("s4:{}", bare(name, "SETTLER_")), in4(In4 { people: vec![n as u16], ..In4::default() }));
    }
    for &(n, name) in symbols(defines::VEHICLE_TYPES) {
        put(format!("s4:{}", bare(name, "VEHICLE_")), in4(In4 { vehicles: vec![n as u8], ..In4::default() }));
    }
    for (n, name) in (0u8..).zip(SPELLS_4) {
        put(format!("s4:spell_{name}"), in4(In4 { spells: vec![n], ..In4::default() }));
    }
    let in3 = |s3: In3| What { s3, ..What::default() };
    for &good in Good::droppable() {
        put(format!("s3:{}", good.name().to_lowercase()), in3(In3 { goods: vec![good], ..In3::default() }));
    }
    for &kind in BuildingKind::ALL {
        put(format!("s3:{}", kind.name().to_lowercase()), in3(In3 { houses: vec![kind], ..In3::default() }));
    }
    for &kind in MovableKind::ALL {
        let name = bare(kind.name(), "");
        // (many workers are called like the house they work in)
        let worker = if BuildingKind::from_name(kind.name()).is_some() { "_worker" } else { "" };
        put(format!("s3:{name}{worker}"), in3(In3 { people: vec![kind], ..In3::default() }));
    }
    for &spell in Spell::ALL {
        put(format!("s3:spell_{}", snake(&format!("{spell:?}"))), in3(In3 { spells: vec![spell], ..In3::default() }));
    }
    let in2 = |s2: In2| What { s2, ..What::default() };
    for good in goods_2() {
        put(format!("s2:{}", snake(&format!("{good:?}"))), in2(In2 { goods: vec![good], ..In2::default() }));
    }
    for house in houses_2() {
        put(format!("s2:{}", snake(&format!("{house:?}"))), in2(In2 { houses: vec![house], ..In2::default() }));
    }
    for job in people_2() {
        let name = format!("{job:?}");
        let worker = if houses_2().iter().any(|h| format!("{h:?}") == name) { "_worker" } else { "" };
        put(format!("s2:{}{worker}", snake(&name)), in2(In2 { people: vec![job], ..In2::default() }));
    }
    put("s2:ship".into(), in2(In2 { ships: true, ..In2::default() }));
    own.extend(names_wl::all());
    all.extend(own.into_iter().map(|(name, what)| Word { name, text: None, is_group: false, what }));
    all.extend(groups().into_iter().map(|w| Word { what: What { wl: names_wl::of(&w.name), ..w.what }, ..w }));
    let by_name = all.iter().enumerate().map(|(i, w)| (w.name.clone(), i)).collect();
    Words { all, by_name }
});

/// Not what only looks like people in Settlers IV: the souls of dead soldiers.
fn is_somebody(stype: u16) -> bool {
    !(57..=59).contains(&stype)
}

/// Every good once: all shields are the same, and a bucket without water is nothing.
fn goods_2() -> Vec<Good2> {
    Good2::ALL.into_iter().filter(|g| g.counted() == *g && *g != Good2::WaterEmpty).collect()
}

fn houses_2() -> Vec<House2> {
    House2::ALL.into_iter().filter(|b| *b != House2::Unused).collect()
}

/// (Somebody with a boat counts as a carrier and a boat.)
fn people_2() -> Vec<Job> {
    Job::ALL.into_iter().filter(|j| *j != Job::BoatCarrier).collect()
}

/// What several things together are called.
const GROUPS: [(&str, Text); 17] = [
    ("land", ["Land", "Land", "Terreno", "Territoire", "Земля", "土地", "Ziemia"]),
    ("trees", ["Trees", "Bäume", "Árboles", "Arbres", "Деревья", "树木", "Drzewa"]),
    ("rocks", ["Rocks", "Felsen", "Rocas", "Rochers", "Скалы", "岩石", "Skały"]),
    ("goods", ["Goods", "Waren", "Mercancías", "Marchandises", "Товары", "货物", "Towary"]),
    ("food", ["Food", "Nahrung", "Comida", "Nourriture", "Еда", "食物", "Żywność"]),
    ("weapons", ["Weapons", "Waffen", "Armas", "Armes", "Оружие", "武器", "Broń"]),
    ("tools", ["Tools", "Werkzeuge", "Herramientas", "Outils", "Инструменты", "工具", "Narzędzia"]),
    ("buildings", ["Buildings", "Gebäude", "Edificios", "Bâtiments", "Здания", "建筑", "Budynki"]),
    ("towers", ["Towers", "Türme", "Torres", "Tours", "Башни", "塔楼", "Wieże"]),
    ("headquarters", ["Headquarters", "Hauptquartier", "Cuartel general", "Quartier général", "Штаб", "总部", "Kwatera główna"]),
    ("mines", ["Mines", "Bergwerke", "Minas", "Mines", "Шахты", "矿山", "Kopalnie"]),
    ("units", ["Units", "Einheiten", "Unidades", "Unités", "Юниты", "单位", "Jednostki"]),
    ("soldiers", ["Soldiers", "Soldaten", "Soldados", "Soldats", "Солдаты", "士兵", "Żołnierze"]),
    ("workers", ["Workers", "Arbeiter", "Trabajadores", "Ouvriers", "Рабочие", "工人", "Robotnicy"]),
    ("ships", ["Ships", "Schiffe", "Barcos", "Navires", "Корабли", "船只", "Statki"]),
    ("vehicles", ["Vehicles", "Fahrzeuge", "Vehículos", "Véhicules", "Машины", "车辆", "Pojazdy"]),
    ("spells", ["Spells", "Zauber", "Hechizos", "Sorts", "Заклинания", "法术", "Zaklęcia"]),
];

fn groups() -> Vec<Word> {
    let all4 = |last: u16| (1..=last).collect::<Vec<u16>>();
    let people = |f: fn(u16) -> bool| all4(66).into_iter().filter(|&t| is_somebody(t) && f(t)).collect::<Vec<u16>>();
    let kinds = |f: fn(MovableKind) -> bool| MovableKind::ALL.iter().copied().filter(|&k| f(k)).collect::<Vec<_>>();
    let houses = |f: fn(BuildingKind) -> bool| BuildingKind::ALL.iter().copied().filter(|&k| f(k)).collect::<Vec<_>>();
    let goods = |s4: Vec<u8>, s3: &[Good], s2: Vec<Good2>| What {
        s4: In4 { goods: s4, ..In4::default() },
        s3: In3 { goods: s3.to_vec(), ..In3::default() },
        s2: In2 { goods: s2, ..In2::default() },
        ..What::default()
    };
    let build = |s4: Vec<u16>, s3, s2: Vec<House2>| What {
        s4: In4 { houses: s4, ..In4::default() },
        s3: In3 { houses: s3, ..In3::default() },
        s2: In2 { houses: s2, ..In2::default() },
        ..What::default()
    };
    let units = |s4: Vec<u16>, vehicles: &[u8], s3, s2: Vec<Job>, ships| What {
        s4: In4 { people: s4, vehicles: vehicles.to_vec(), ..In4::default() },
        s3: In3 { people: s3, ..In3::default() },
        s2: In2 { people: s2, ships, ..In2::default() },
        ..What::default()
    };
    let houses2 = |f: fn(House2) -> bool| houses_2().into_iter().filter(|&b| f(b)).collect::<Vec<_>>();
    let works2 = |j: &Job| !SOLDIERS.contains(j) && !matches!(j, Job::Helper | Job::Planner | Job::Builder | Job::Geologist | Job::Scout | Job::PackDonkey);
    let is_mine2 = |b: House2| matches!(b, House2::GraniteMine | House2::CoalMine | House2::IronMine | House2::GoldMine);
    // (diggers and builders are workers as little as carriers: every carrier can be one)
    let works = |k: MovableKind| k.needs_own_ground() && !matches!(k, M::Bearer | M::Digger | M::Bricklayer);
    let spells = What { s4: In4 { spells: (0..8).collect(), ..In4::default() }, s3: In3 { spells: Spell::ALL.to_vec(), ..In3::default() }, ..What::default() };
    let list = [
        ("land", What { land: true, ..What::default() }),
        ("trees", What { trees: true, ..What::default() }),
        ("rocks", What { rocks: true, ..What::default() }),
        ("goods", goods((1..=42).collect(), Good::droppable(), goods_2())),
        ("food", goods(vec![9, 11, 24], &[Good::Bread, Good::Fish, Good::Meat], vec![Good2::Bread, Good2::Fish, Good2::Meat])),
        ("weapons", goods(vec![34, 8, 3, 5, 6, 38], &Good::ALL_WEAPONS, vec![Good2::Sword, Good2::ShieldRomans])),
        ("tools", goods(vec![4, 18, 25, 27, 28, 29, 31], &Good::TOOLS, goods_2().into_iter().filter(|g| g.is_tool() && !matches!(g, Good2::Water | Good2::Boat)).collect())),
        ("buildings", build(all4(82), BuildingKind::ALL.to_vec(), houses_2())),
        ("towers", build(vec![46, 47, 48], houses(BuildingKind::is_military), houses2(House2::is_military))),
        // (in Settlers III and IV everybody begins with a tower)
        ("headquarters", build(vec![], vec![], vec![House2::Headquarters])),
        ("mines", build((14..=18).collect(), houses(BuildingKind::is_mine), houses2(is_mine2))),
        ("units", units(people(|_| true), &[1, 2, 3, 4, 5], MovableKind::ALL.to_vec(), people_2(), true)),
        ("soldiers", units(people(|t| matches!(t, 29..=44 | 61..=63)), &[], kinds(MovableKind::is_soldier), SOLDIERS.to_vec(), false)),
        ("workers", units(people(|t| matches!(t, 4..=28 | 53 | 64 | 65)), &[], kinds(works), people_2().into_iter().filter(works2).collect(), false)),
        ("ships", units(vec![], &[1, 2, 3], kinds(MovableKind::is_ship), vec![], true)),
        ("vehicles", units(vec![], &[4, 5], kinds(MovableKind::is_machine), vec![], false)),
        ("spells", spells),
    ];
    let text = |name: &str| GROUPS.iter().find(|g| g.0 == name).map(|g| &g.1);
    list.into_iter().map(|(name, what)| Word { name: name.into(), text: text(name), is_group: true, what }).collect()
}

/// Everything there is a word for.
pub fn all() -> &'static [Word] {
    &WORDS.all
}

pub fn find(name: &str) -> Option<&'static Word> {
    let words = &*WORDS;
    let at = words.by_name.get(name).or_else(|| words.by_name.get(&plain(name)))?;
    words.all.get(*at)
}

/// What several words are together.
pub fn together(words: &[&Word]) -> What {
    let mut all = What::default();
    words.iter().for_each(|w| all.add(&w.what));
    all
}

/// Something of the rules, to be given its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    Good4(u8),
    House4(u16),
    Unit4(u16),
    Vehicle4(u8),
    Spell4(u8),
    Good3(Good),
    House3(BuildingKind),
    Unit3(MovableKind),
    Spell3(Spell),
    Good2(Good2),
    House2(House2),
    Unit2(Job),
    Ship2,
    GoodWl(&'static str),
    HouseWl(&'static str),
    UnitWl(&'static str),
    ShipWl,
}

/// The name that all games have for it if there is one, else that of its own game.
pub fn name_of(thing: Thing) -> &'static str {
    static NAMES: LazyLock<HashMap<Thing, &'static str>> = LazyLock::new(|| {
        fn is_later(t: &Thing) -> bool {
            use Thing::{Good2, GoodWl, House2, HouseWl, Ship2, ShipWl, Unit2, UnitWl};
            matches!(t, Good2(_) | House2(_) | Unit2(_) | Ship2 | GoodWl(_) | HouseWl(_) | UnitWl(_) | ShipWl)
        }
        let mut words: Vec<&Word> = all().iter().filter(|w| !w.is_group).collect();
        // (beer is a drink for the temple, too: the narrower word says more)
        let size = |w: &Word| things(&w.what).len();
        words.sort_by_key(|w| (w.text.is_none(), size(w)));
        let mut names = HashMap::new();
        let mut call = |words: &[&'static Word], fits: fn(&Thing) -> bool| {
            for w in words {
                things(&w.what).into_iter().filter(fits).for_each(|t| _ = names.entry(t).or_insert(w.name.as_str()));
            }
        };
        call(&words, |t| !is_later(t));
        // (a watchtower is a tower, as in all other games)
        let missing = |w: &Word| [GameId::S2, GameId::S3, GameId::S4, GameId::Wl].into_iter().filter(|g| !w.what.is_in(*g)).count();
        words.sort_by_key(|w| (w.text.is_none(), missing(w), size(w)));
        call(&words, is_later);
        names
    });
    NAMES.get(&thing).copied().unwrap_or("")
}

/// The name in its own game, which says most: there is one for everything.
pub fn own_name(thing: Thing) -> &'static str {
    static NAMES: LazyLock<HashMap<Thing, &'static str>> = LazyLock::new(|| {
        let own = all().iter().filter(|w| !w.is_group && w.text.is_none());
        own.flat_map(|w| things(&w.what).into_iter().map(|t| (t, w.name.as_str()))).collect()
    });
    NAMES.get(&thing).copied().unwrap_or("")
}

/// The name that all games have for something called like this in one of them.
pub fn common_name(own: &str) -> &str {
    let thing = find(own).and_then(|w| things(&w.what).first().copied());
    thing.map(name_of).filter(|n| !n.is_empty()).unwrap_or(own)
}

fn things(w: &What) -> Vec<Thing> {
    let s4 = w.s4.goods.iter().map(|&x| Thing::Good4(x)).chain(w.s4.houses.iter().map(|&x| Thing::House4(x)));
    let s4 = s4.chain(w.s4.people.iter().map(|&x| Thing::Unit4(x))).chain(w.s4.vehicles.iter().map(|&x| Thing::Vehicle4(x)));
    let s4 = s4.chain(w.s4.spells.iter().map(|&x| Thing::Spell4(x)));
    let s3 = w.s3.goods.iter().map(|&x| Thing::Good3(x)).chain(w.s3.houses.iter().map(|&x| Thing::House3(x)));
    let s3 = s3.chain(w.s3.people.iter().map(|&x| Thing::Unit3(x))).chain(w.s3.spells.iter().map(|&x| Thing::Spell3(x)));
    let s2 = w.s2.goods.iter().map(|&x| Thing::Good2(x)).chain(w.s2.houses.iter().map(|&x| Thing::House2(x)));
    let s2 = s2.chain(w.s2.people.iter().map(|&x| Thing::Unit2(x))).chain(w.s2.ships.then_some(Thing::Ship2));
    let wl = w.wl.goods.iter().map(|&x| Thing::GoodWl(x)).chain(w.wl.houses.iter().map(|&x| Thing::HouseWl(x)));
    let wl = wl.chain(w.wl.people.iter().map(|&x| Thing::UnitWl(x))).chain(w.wl.ships.then_some(Thing::ShipWl));
    s4.chain(s3).chain(s2).chain(wl).collect()
}

/// In a language; a word without texts as it is written.
pub fn say(name: &str, language: &str) -> String {
    match find(name) {
        Some(Word { text: Some(text), .. }) => common::say(text, language).into(),
        _ => name.split_once(':').map_or(name, |x| x.1).replace('_', " "),
    }
}

/// So many letters must be changed, added, left out or swapped with the next one.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            rows[i][j] = if i == 0 || j == 0 {
                i + j
            } else {
                let same = usize::from(a[i - 1] != b[j - 1]);
                let mut best = (rows[i - 1][j] + 1).min(rows[i][j - 1] + 1).min(rows[i - 1][j - 1] + same);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    best = best.min(rows[i - 2][j - 2] + 1);
                }
                best
            };
        }
    }
    rows[a.len()][b.len()]
}

/// `. Did you mean "board"?`, or nothing.
pub fn did_you_mean<'a>(wrong: &str, there: impl IntoIterator<Item = &'a str>) -> String {
    let wrong = plain(wrong);
    let most = (wrong.chars().count() / 3).clamp(1, 3);
    let near = there.into_iter().map(|w| (distance(&wrong, w.split_once(':').map_or(w, |x| if wrong.contains(':') { w } else { x.1 })), w));
    match near.filter(|n| n.0 <= most).min_by_key(|n| (n.0, n.1.contains(':'))) {
        Some((_, w)) => format!(". Did you mean \"{w}\"?"),
        None => String::new(),
    }
}

/// Why this is no word.
pub fn unknown(name: &str) -> String {
    format!("there is no \"{name}\"{}", did_you_mean(name, all().iter().map(|w| w.name.as_str())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_there_once_and_leads_somewhere() {
        let mut names: Vec<&str> = all().iter().map(|w| w.name.as_str()).collect();
        assert!(names.iter().all(|n| *n == plain(n)), "{names:?}");
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count);
        assert!(all().iter().all(|w| [GameId::S2, GameId::S3, GameId::S4, GameId::Wl].iter().any(|g| w.what.is_in(*g))));
        let in3 = HOUSES_3.iter().map(|x| x.0).chain(GOODS_3.iter().map(|x| x.0)).collect::<Vec<_>>();
        let in2 = HOUSES_2.iter().map(|x| x.0).chain(GOODS_2.iter().map(|x| x.0)).chain(PEOPLE_2.iter().map(|x| x.0)).collect();
        for table in [in3, HOUSES_4.iter().map(|x| x.0).collect(), in2] {
            assert!(table.iter().all(|n| find(n).is_some_and(|w| w.text.is_some())), "{table:?}");
        }
    }

    #[test]
    fn things_have_the_name_of_all_games() {
        for (thing, name) in [
            (Thing::Good4(7), "board"),
            (Thing::Good4(30), "animal"),
            (Thing::Good4(5), "s4:battleaxe"),
            (Thing::House4(46), "tower"),
            (Thing::House4(55), "harbour"),
            (Thing::House4(35), "s4:vinyard"),
            (Thing::House4(70), "statue"),
            (Thing::Unit4(31), "swordsman"),
            (Thing::Unit4(4), "s4:woodcutter"),
            (Thing::Vehicle4(4), "war_machine"),
            (Thing::Good3(Good::Plank), "board"),
            (Thing::Good3(Good::Keg), "beer"),
            (Thing::Good3(Good::Wine), "temple_drink"),
            (Thing::House3(BuildingKind::Tower), "tower"),
            (Thing::House3(BuildingKind::GemsMine), "s3:gemsmine"),
            (Thing::Unit3(MovableKind::Bowman3), "bowman"),
            (Thing::Unit3(MovableKind::Stonecutter), "s3:stonecutter_worker"),
            (Thing::Spell3(Spell::RomanEye), "s3:spell_roman_eye"),
            (Thing::House2(House2::Barracks), "hut"),
            (Thing::House2(House2::Watchtower), "tower"),
            (Thing::House2(House2::Headquarters), "s2:headquarters"),
            (Thing::Unit2(Job::General), "swordsman"),
            (Thing::Unit2(Job::Woodcutter), "s2:woodcutter_worker"),
            (Thing::Good2(Good2::ShieldRomans), "shield"),
            (Thing::Good2(Good2::Coins), "gold"),
            (Thing::Good2(Good2::Gold), "gold_ore"),
            (Thing::House2(House2::Mint), "gold_smelter"),
            (Thing::Ship2, "trade_ship"),
            (Thing::HouseWl("barbarians_lumberjacks_hut"), "woodcutter"),
            (Thing::HouseWl("empire_tower"), "tower"),
            (Thing::HouseWl("empire_barrier"), "wl:empire_barrier"),
            (Thing::HouseWl("amazons_furnace"), "gold_smelter"),
            (Thing::UnitWl("atlanteans_soldier"), "swordsman"),
            (Thing::UnitWl("atlanteans_horse"), "donkey"),
            (Thing::GoodWl("planks"), "board"),
            (Thing::GoodWl("trident_long"), "wl:trident_long"),
            (Thing::ShipWl, "trade_ship"),
        ] {
            assert_eq!(name_of(thing), name);
        }
        let first = find("headquarters").unwrap();
        assert_eq!((first.what.s2.houses.len(), first.what.wl.houses.len(), first.what.s4.houses.len()), (1, 7, 0));
        let medics = find("s4:medic").unwrap();
        assert_eq!(medics.what.s4.people, [35, 36, 37]);
        assert!(all().iter().flat_map(|w| things(&w.what)).all(|t| !name_of(t).is_empty() && own_name(t).contains(':')));
        assert_eq!((common_name("s4:guardtowersmall"), common_name("coal"), common_name("s3:gemsmine")), ("tower", "coal", "s3:gemsmine"));
    }

    #[test]
    fn wrong_words_get_a_hint() {
        assert_eq!(unknown("borad"), "there is no \"borad\". Did you mean \"board\"?");
        assert_eq!(unknown("Swordsmen"), "there is no \"Swordsmen\". Did you mean \"swordsman\"?");
        assert_eq!(unknown("s4:medik"), "there is no \"s4:medik\". Did you mean \"s4:medic\"?");
        assert_eq!(unknown("spaceship"), "there is no \"spaceship\"");
        assert_eq!(find("Iron-mine").unwrap().name, "iron_mine");
    }

    #[test]
    fn words_are_said_in_the_readers_language() {
        assert_eq!(say("swordsman", "de"), "Schwertkämpfer");
        assert_eq!(say("s3:gemsmine", "fr"), "gemsmine");
        assert_eq!(say("soldiers", "de"), "Soldaten");
        assert!(all().iter().all(|w| !w.is_group || w.text.is_some()));
    }
}
